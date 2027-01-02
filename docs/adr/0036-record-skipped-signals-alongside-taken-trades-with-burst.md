# ADR-0036: Record Skipped Signals Alongside Taken Trades with Burst Coalescing

- **Original ID:** `ADR-C08-01`
- **Status:** Proposed
- **Component:** [C08 Ledger](../spec/components/C08_decision_ledger_post_exit_rl.md)
- **Owning Spec Section:** [`ADR-C08-01` — Record Skipped Signals Alongside Taken Trades with Burst Coalescing](../spec/components/C08_decision_ledger_post_exit_rl.md#adr-c08-01--record-skipped-signals-alongside-taken-trades-with-burst-coalescing)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Logging only executed trades creates severe survivorship/selection bias: C05 ML filters, C06 regime switches, and C16 constraints can silently reject profitable setups without anyone noticing. Conversely, logging raw uncoalesced skips during volatile choppy markets can flood PostgreSQL with tens of thousands of identical rejected ticks per minute.
- **Decision:** Persist all blocked signals alongside taken trades and score them through the exact same C11 post-exit counterfactual pipeline, while coalescing identical `(strategy_id, instrument_key, bar_epoch_sec, block_reason)` skips within `skip_coalesce_window_sec` (`60s` default) and preserving exact `skip_count`. Taken trades remain `100%` lossless and never coalesce.
- **Alternatives Considered:** (1) Log taken trades only (rejected: makes ML/filter ROI unmeasurable). (2) Store every raw skipped tick without coalescing (rejected: risk of Postgres write amplification during signal storms).
- **Consequences:** Honest counterfactual evaluation of every filter in TrueFill with bounded disk growth (`<= 50_000` coalesced skip rows/day).
