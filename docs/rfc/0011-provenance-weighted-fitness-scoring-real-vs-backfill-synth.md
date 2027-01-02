# RFC-0011: Provenance-Weighted Fitness Scoring (`REAL` vs `BACKFILL_SYNTH`)

- **Original ID:** `RFC-C04-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C04 Strategy](../spec/components/C04_automated_strategy_discovery.md)
- **Owning Spec Section:** [`RFC-C04-01` — Provenance-Weighted Fitness Scoring (`REAL` vs `BACKFILL_SYNTH`)](../spec/components/C04_automated_strategy_discovery.md#rfc-c04-01--provenance-weighted-fitness-scoring-real-vs-backfill_synth)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Weight per-trade returns inside evolutionary `raw_score` by tick provenance: `w(LIVE_REAL=1) = 1.00`, `w(HIST_REAL=2) = 0.95`, `w(BACKFILL_SYNTH=3) = 0.60`, `w(FULL_SYNTH=4) = 0.25`. Combined with the hard Stage-6 `real_only_sharpe >= 0.80` gate, this extracts multi-year structural information from Black-76 backfilled chains while penalizing synthetic-only artifacts during search.
