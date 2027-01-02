# ADR-0020: Deterministic 4-Snapshot SEBI Peak-Margin Modeling Inside Backtests

- **Original ID:** `ADR-C03-03`
- **Status:** Proposed
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md)
- **Owning Spec Section:** [`ADR-C03-03` — Deterministic 4-Snapshot SEBI Peak-Margin Modeling Inside Backtests](../spec/components/C03_indian_rms_span_charges.md#adr-c03-03--deterministic-4-snapshot-sebi-peak-margin-modeling-inside-backtests)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** A strategy that opens a huge unhedged intraday position and closes it before EOD looks margin-free in naive EOD backtesters, but incurs severe SEBI intraday peak-margin penalties live.
- **Decision:** Sample 4 deterministic intraday timestamps per day from C09's seeded `ChaCha8Rng` (one per official exchange window) and compute full SPAN peak margin + SEBI penalty slabs inside backtests.
- **Alternatives Considered:** Check margin only at EOD (rejected: hides intraday leverage blowups).
- **Consequences:** Backtest PnL and tearsheets reflect true SEBI peak-margin compliance and remain 100% reproducible.
