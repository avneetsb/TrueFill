# ADR-0091: Zero-Tuning Lightweight Edge Probe Isolated From C14 `global_n`

- **Original ID:** `ADR-C22-03`
- **Status:** Proposed
- **Component:** [C22 Screener](../spec/components/C22_autonomous_instrument_screener.md)
- **Owning Spec Section:** [`ADR-C22-03` — Zero-Tuning Lightweight Edge Probe Isolated From C14 `global_n`](../spec/components/C22_autonomous_instrument_screener.md#adr-c22-03--zero-tuning-lightweight-edge-probe-isolated-from-c14-global_n)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Screening candidates with optimized backtests before C04/C17 discovery silently introduces selection bias (p-hacking) that escapes [C14 `cumulative_unique_trials_n`](../spec/components/C14_permutation_search_registry.md).
- **Decision:** Cap `S_edge_probe` at `5%` (`500 bps`) using a fixed, zero-parameter statistical formula evaluated strictly on rolling causal windows; forbid `tf-screener` from importing `tf-ledger::registry` or touching holdout splits.
- **Alternatives Considered:** (1) Run mini-WFO sweeps during screening (rejected: explodes multiple-testing bias and overnight compute). (2) Omit tradability signal completely (rejected: wastes Tier-A slots on structurally noisy untradable names).
- **Consequences:** Mild tie-break signal for genuinely tradable instruments with zero contamination of C14 DSR math.
